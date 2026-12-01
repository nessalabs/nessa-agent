import { useEffect, useRef, useState, type KeyboardEvent, type MouseEvent } from "react"
import { inNewTab, type OpenIssue } from "./open-issue"
import { VirtualList } from "@nessa-ui/react/virtual-list"
import type { IssueCard } from "@nessa/client"
import { groupLabels, type ListRow } from "../model/issue-list"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { selectGateway } from "../../workspace/adapters/store/selectors"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { parseQualifiedId } from "../../workspace/model/gateway-id"
import { LeadName, useAge, useLead } from "./issue-card"
import { NeedsYouMark, StatusRing } from "./issue-glyphs"

export const listRowHeight = 40

const overscan = 8

export function IssuesList({
  projectOf,
  rows,
  pending,
  onOpen,
  onPeek,
  startAt,
}: {
  projectOf: (card: IssueCard) => string
  rows: readonly ListRow<IssueCard>[]
  pending: (issueId: string) => boolean
  onOpen: OpenIssue
  onPeek: (issueId: string) => void
  startAt?: string | null
}) {
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const focused = document.activeElement
    if (!focused || focused === document.body) box.current?.focus({ preventScroll: true })
  }, [])
  const [height, setHeight] = useState(480)
  const [active, setActive] = useState<string | null>(startAt ?? null)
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
  const activeIndex = active
    ? rows.findIndex((row) => row.kind === "issue" && row.card.issueId === active)
    : -1
  const shown = activeIndex >= 0 ? active : null
  const shownTop = Math.min(top, Math.max(0, rows.length * listRowHeight - height))
  const mounted =
    activeIndex >= 0 &&
    activeIndex >= Math.floor(shownTop / listRowHeight) - overscan &&
    activeIndex < Math.ceil((shownTop + height) / listRowHeight) + overscan
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.metaKey || event.ctrlKey || event.altKey) return
    if (event.key === "j" || event.key === "ArrowDown") step(1)
    else if (event.key === "k" || event.key === "ArrowUp") step(-1)
    else if (event.key === "Enter" && shown) onOpen(shown)
    else if (event.key === " " && shown) onPeek(shown)
    else return
    event.preventDefault()
  }
  return (
    <div
      ref={box}
      className="issues-list"
      role="listbox"
      aria-label="Tasks"
      aria-activedescendant={mounted ? `issue-row-${shown}` : undefined}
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
              <span className="issues-count nessa-count">{row.count}</span>
            </div>
          ) : (
            <ListRowView
              project={projectOf(row.card)}
              card={row.card}
              status={row.status}
              first={row.first}
              last={row.last}
              active={row.card.issueId === active}
              pending={pending(row.card.issueId)}
              onClick={(event) => {
                setActive(row.card.issueId)
                onOpen(row.card.issueId, inNewTab(event))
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
  onClick: (event: MouseEvent<HTMLElement>) => void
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
            <span
              className="issues-list-subs"
              aria-label={`${card.doneChildren} of ${card.childCount} sub-tasks done`}
            >
              {card.doneChildren}/{card.childCount}
            </span>
          ) : null}
        </span>
        <span className="issue-decide">{lead.state === "waiting" ? "Decide" : ""}</span>
        <LeadName project={project} card={card} />
        {card.lead ? <RunsOn project={project} /> : <span />}
        <span className="issue-age">{age}</span>
      </div>
    </div>
  )
}

function RunsOn({ project }: { project: string }) {
  const cloud = useWorkspaceSelector(
    (state) =>
      selectGateway(state, parseQualifiedId(project).gatewayId)?.cloudBox !== undefined,
  )
  return (
    <span
      className="issues-list-place"
      data-place={cloud ? "cloud" : "local"}
      title={cloud ? "Runs in the cloud" : "Runs on this computer"}
    >
      <DesktopIcon name={cloud ? "cloudDevice" : "device"} size={14} />
      <span className="sr-only">
        {cloud ? "Runs in the cloud" : "Runs on this computer"}
      </span>
    </span>
  )
}
