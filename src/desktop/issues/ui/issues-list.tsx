/**
 * The list: the tab's issues grouped by where they stand, those waiting on
 * the person first, each group a quiet rounded surface under its heading.
 * Windowed, so thousands draw only what is in view. J and K move, Enter opens
 * the issue, Space peeks.
 */
import { useEffect, useRef, useState, type KeyboardEvent } from "react"
import { VirtualList } from "@nessa-ui/react/virtual-list"
import type { IssueCard } from "@nessa/client"
import { groupLabels, type ListRow } from "../model/issue-list"
import { LeadName, useAge, useLead } from "./issue-card"
import { NeedsYouMark, StatusRing } from "./issue-glyphs"

export const listRowHeight = 40

/** Rows kept mounted beyond those in view, each way. */
const overscan = 8

export function IssuesList({
  project,
  rows,
  pending,
  onOpen,
  onPeek,
}: {
  project: string
  rows: readonly ListRow<IssueCard>[]
  pending: (issueId: string) => boolean
  onOpen: (issueId: string) => void
  onPeek: (issueId: string) => void
}) {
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
        getKey={(row) => (row.kind === "group" ? `group-${row.group}` : row.card.issueId)}
        rowHeight={listRowHeight}
        height={height}
        overscan={overscan}
      >
        {(row) =>
          row.kind === "group" ? (
            <div className="issues-list-group" role="presentation" data-group={row.group}>
              {row.group === "waiting" ? (
                <NeedsYouMark />
              ) : (
                <StatusRing status={row.group} />
              )}
              <span>{groupLabels[row.group]}</span>
              <span className="issues-count">{row.count}</span>
            </div>
          ) : (
            <ListRowView
              project={project}
              card={row.card}
              status={row.status}
              first={row.first}
              last={row.last}
              active={row.card.issueId === active}
              pending={pending(row.card.issueId)}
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

function ListRowView({
  project,
  card,
  status,
  first,
  last,
  active,
  pending,
  onClick,
}: {
  project: string
  card: IssueCard
  status: string
  first: boolean
  last: boolean
  active: boolean
  pending: boolean
  onClick: () => void
}) {
  const lead = useLead(project, card)
  const age = useAge(card.updatedAt)
  return (
    <div
      className="issues-list-cell"
      data-first={first || undefined}
      data-last={last || undefined}
    >
      <div
        id={`issue-row-${card.issueId}`}
        role="option"
        aria-selected={active}
        className="issues-list-row"
        data-active={active || undefined}
        data-pending={pending || undefined}
        onClick={onClick}
      >
        <StatusRing status={status} />
        <span className="issue-number">{card.number}</span>
        <span className="issue-title">{card.title}</span>
        <span className="issues-list-labels">
          {card.childCount > 0 ? (
            <span className="issues-list-subs">
              {card.childCount} {card.childCount === 1 ? "sub-issue" : "sub-issues"}
            </span>
          ) : null}
          {card.labels.map((label) => (
            <span key={label}>{label}</span>
          ))}
        </span>
        <span className="issue-decide">{lead.state === "waiting" ? "Decide" : ""}</span>
        <LeadName project={project} card={card} />
        <span className="issue-age">{age}</span>
      </div>
    </div>
  )
}
