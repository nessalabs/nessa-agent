/**
 * The list: the project's issues grouped by where they stand, newest first in
 * each group, windowed so thousands draw only what is in view. J and K move,
 * Enter opens the issue, Space peeks.
 */
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react"
import { VirtualList } from "@nessa-ui/react/virtual-list"
import type { IssueCard } from "@nessa/client"
import { shownStatus } from "../model/issue-copy"
import { statusLabels, type IssueStatusId } from "../model/board"
import type { IssuesCopy } from "../adapters/store/issues-slice"
import { useLead } from "./issue-card"

const order: readonly IssueStatusId[] = ["working", "review", "todo", "backlog", "done"]

type Row =
  | { kind: "group"; status: IssueStatusId; count: number }
  | { kind: "issue"; card: IssueCard; status: IssueStatusId }

export const listRowHeight = 44

export function listRows(copy: IssuesCopy): Row[] {
  const groups = new Map<IssueStatusId, IssueCard[]>()
  for (const card of Object.values(copy.held)) {
    const status = shownStatus(copy, card) as IssueStatusId
    if (!order.includes(status)) continue
    const group = groups.get(status) ?? []
    group.push(card)
    groups.set(status, group)
  }
  const rows: Row[] = []
  for (const status of order) {
    const cards = groups.get(status)
    if (!cards?.length) continue
    cards.sort((a, b) => b.number - a.number)
    rows.push({ kind: "group", status, count: cards.length })
    for (const card of cards) rows.push({ kind: "issue", card, status })
  }
  return rows
}

/** Rows kept mounted beyond those in view, each way. */
const overscan = 8

export function IssuesList({
  project,
  copy,
  onOpen,
  onPeek,
}: {
  project: string
  copy: IssuesCopy
  onOpen: (issueId: string) => void
  onPeek: (issueId: string) => void
}) {
  const rows = useMemo(() => listRows(copy), [copy])
  const box = useRef<HTMLDivElement>(null)
  const [height, setHeight] = useState(480)
  const [active, setActive] = useState<string | null>(null)
  const list = useRef<HTMLElement>(null)
  const [top, setTop] = useState(0)
  useEffect(() => {
    const element = box.current
    if (!element) return
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setHeight(Math.max(listRowHeight, Math.floor(entry.contentRect.height)))
    })
    observer.observe(element)
    return () => observer.disconnect()
  }, [])
  const issueRows = rows.filter((row) => row.kind === "issue")
  const step = (by: number) => {
    if (issueRows.length === 0) return
    const at = issueRows.findIndex((row) => row.card.issueId === active)
    const next = issueRows[Math.min(issueRows.length - 1, Math.max(0, at + by))]
    if (!next) return
    setActive(next.card.issueId)
    const index = rows.indexOf(next)
    const element = list.current
    if (element) {
      const at = index * listRowHeight
      if (at < element.scrollTop) element.scrollTop = at
      else if (at + listRowHeight > element.scrollTop + element.clientHeight)
        element.scrollTop = at + listRowHeight - element.clientHeight
    }
  }
  // The active row is named only while the list has it mounted: a row the
  // person scrolled far from is not in the page, and an id naming nothing
  // leaves a screen reader on no option.
  const activeIndex = active
    ? rows.findIndex((row) => row.kind === "issue" && row.card.issueId === active)
    : -1
  // The same window VirtualList draws: its height is ours, its offset clamped
  // to the last screenful.
  const shownTop = Math.min(top, Math.max(0, rows.length * listRowHeight - height))
  const mounted =
    activeIndex >= 0 &&
    activeIndex >= Math.floor(shownTop / listRowHeight) - overscan &&
    activeIndex < Math.ceil((shownTop + height) / listRowHeight) + overscan
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.metaKey || event.ctrlKey || event.altKey) return
    if (event.key === "j" || event.key === "ArrowDown") step(1)
    else if (event.key === "k" || event.key === "ArrowUp") step(-1)
    else if (event.key === "Enter" && active) onOpen(active)
    else if (event.key === " " && active) onPeek(active)
    else return
    event.preventDefault()
  }
  return (
    <div
      ref={box}
      className="issues-list"
      role="listbox"
      aria-label="Issues"
      aria-activedescendant={mounted ? `issue-row-${active}` : undefined}
      tabIndex={0}
      onKeyDown={onKeyDown}
    >
      <VirtualList
        ref={list}
        className="issues-list-rows"
        onScroll={(event) => setTop(event.currentTarget.scrollTop)}
        items={rows}
        getKey={(row) =>
          row.kind === "group" ? `group-${row.status}` : row.card.issueId
        }
        rowHeight={listRowHeight}
        height={height}
        overscan={overscan}
      >
        {(row) =>
          row.kind === "group" ? (
            <div
              className="issues-list-group"
              role="presentation"
              data-status={row.status}
            >
              <span
                className="issues-column-ring"
                data-status={row.status}
                aria-hidden="true"
              />
              <span>{statusLabels[row.status]}</span>
              <span className="issues-column-count">{row.count}</span>
            </div>
          ) : (
            <ListRow
              project={project}
              card={row.card}
              status={row.status}
              active={row.card.issueId === active}
              pending={Object.hasOwn(copy.pending, row.card.issueId)}
              onClick={() => {
                setActive(row.card.issueId)
                onOpen(row.card.issueId)
              }}
            />
          )
        }
      </VirtualList>
    </div>
  )
}

function ListRow({
  project,
  card,
  status,
  active,
  pending,
  onClick,
}: {
  project: string
  card: IssueCard
  status: IssueStatusId
  active: boolean
  pending: boolean
  onClick: () => void
}) {
  const lead = useLead(project, card)
  return (
    <div
      id={`issue-row-${card.issueId}`}
      role="option"
      aria-selected={active}
      className="issues-list-row"
      data-active={active || undefined}
      data-pending={pending || undefined}
      onClick={onClick}
    >
      <span className="issues-column-ring" data-status={status} aria-hidden="true" />
      <span className="issue-number">{card.number}</span>
      <span className="issue-title">{card.title}</span>
      <span className="issues-list-labels">{card.labels.join("  ")}</span>
      <span className="issue-lead-name">
        {lead.threadId ? (lead.title ?? "Lead thread") : "No one"}
      </span>
      {lead.state === "waiting" ? (
        <span className="issue-lead-state">waiting on you</span>
      ) : null}
    </div>
  )
}
